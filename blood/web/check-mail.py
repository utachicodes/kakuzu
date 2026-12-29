#!/usr/bin/env python3
"""A mail server that keeps what it is sent, for check-mail.sh. It behaves well or badly, as told.

check-mail.py PORT OUT_DIR MODE [CERT KEY]
MODE: plain, tls, starttls, no-starttls, early (talks before the line is safe), refuse (says no to every letter),
busy (says later), silent, login (offers only AUTH LOGIN)"""
import base64, pathlib, socketserver, ssl, sys, time

port, out, mode = int(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
context = None
if len(sys.argv) > 4:
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(sys.argv[4], sys.argv[5])


class Mail(socketserver.BaseRequestHandler):
    def handle(self):
        try:
            self.talk()
        except (OSError, ssl.SSLError, EOFError) as e:
            note(f"broken {type(e).__name__}")

    def line(self):
        got = self.file.readline()
        if not got:
            raise EOFError
        return got.decode().rstrip("\r\n")

    def say(self, text):
        self.sock.sendall(text.encode() + b"\r\n")

    def lock(self):
        self.sock = context.wrap_socket(self.sock, server_side=True)
        self.file = self.sock.makefile("rb")
        note("locked " + self.sock.version())

    def talk(self):
        self.sock, self.file, safe = self.request, self.request.makefile("rb"), False
        note("call")
        if mode == "silent":
            time.sleep(40)
            return
        if mode == "tls":
            self.lock()
            safe = True
        self.say("220 test")
        sender = to = ""
        while True:
            said = self.line()
            verb = said.split(" ")[0].upper()
            if verb == "EHLO":
                offer = [] if safe or mode in ("plain", "no-starttls", "refuse", "busy", "login") else ["STARTTLS"]
                offer.append("AUTH LOGIN" if mode == "login" else "AUTH PLAIN LOGIN")
                for o in ["test"] + offer:
                    self.say("250-" + o)
                self.say("250 8BITMIME")
            elif verb == "STARTTLS":
                self.say("220 go ahead\r\n250 AUTH PLAIN" if mode == "early" else "220 go ahead")
                self.lock()
                safe = True
            elif said.upper().startswith("AUTH PLAIN "):
                note(f"signed in {base64.b64decode(said[11:])!r} safe={safe}")
                self.say("235 ok")
            elif said.upper() == "AUTH LOGIN":
                self.say("334 VXNlcm5hbWU6")
                user = base64.b64decode(self.line())
                self.say("334 UGFzc3dvcmQ6")
                note(f"login {user!r} {base64.b64decode(self.line())!r}")
                self.say("235 ok")
            elif verb == "MAIL":
                sender = said
                self.say("250 ok")
            elif verb == "RCPT":
                to = said
                self.say({"refuse": "550 no such person", "busy": "451 try later"}.get(mode, "250 ok"))
            elif verb == "DATA":
                self.say("354 go")
                body = []
                while (l := self.line()) != ".":
                    body.append(l)
                n = len(list(out.glob("*.eml")))
                (out / f"{n}.eml").write_text("\n".join([sender, to, *body]))
                note("letter")
                self.say("250 kept")
            elif verb == "QUIT":
                self.say("221 bye")
                return
            else:
                note("odd " + said)
                self.say("500 what")


def note(text):
    with (out / "log").open("a") as f:
        f.write(text + "\n")


socketserver.ThreadingTCPServer.allow_reuse_address = True
socketserver.ThreadingTCPServer.daemon_threads = True
with socketserver.ThreadingTCPServer(("127.0.0.1", port), Mail) as s:
    (out / "ready").touch()
    s.serve_forever()
