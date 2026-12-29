#!/usr/bin/env python3
"""Stands in for GitHub and Google, for check-services.sh.

check-services.py PORT DIR CERT KEY
DIR/mode says how to behave: good, unverified, slow, wrong-nonce, chunked, garbage. DIR/who is the person's number and address."""
import base64, hashlib, http.server, json, pathlib, ssl, sys, time, urllib.parse as u

port, box = int(sys.argv[1]), pathlib.Path(sys.argv[2])
codes, me = {}, f"https://localhost:{port}"


def b64(b):
    return base64.urlsafe_b64encode(b).rstrip(b"=").decode()


class Service(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        with open(box / "log", "a") as f:
            f.write(self.command + " " + self.path.split("?")[0] + "\n")

    def answer(self, value, status=200, headers=()):
        body = value if isinstance(value, bytes) else json.dumps(value).encode()
        self.send_response(status)
        for h in headers:
            self.send_header(*h)
        if (box / "mode").read_text() == "chunked":
            self.send_header("Transfer-Encoding", "chunked")
            self.end_headers()
            for i in range(0, len(body), 7):
                part = body[i : i + 7]
                self.wfile.write(b"%x\r\n%s\r\n" % (len(part), part))
                self.wfile.flush()
            self.wfile.write(b"0\r\n\r\n")
        else:
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    def do_GET(self):
        path, q = self.path.split("?")[0], dict(u.parse_qsl(u.urlsplit(self.path).query))
        number, email = (box / "who").read_text().split()
        if path in ("/login/oauth/authorize", "/o/oauth2/v2/auth"):
            assert q["client_id"] == "app-id" and q["code_challenge_method"] == "S256" and q["response_type"] == "code"
            code = f"code {len(codes)}&x"
            codes[code] = q
            self.answer(b"", 302, [("Location", q["redirect_uri"] + "?" + u.urlencode({"code": code, "state": q["state"]}))])
        elif self.headers["Authorization"] != "Bearer key-1":
            self.answer({"message": "Bad credentials"}, 401)
        elif path == "/api/v3/user":
            self.answer({"login": "ada", "id": int(number), "email": None})
        elif path == "/api/v3/user/emails":
            self.answer([{"email": "old@x.y", "primary": False, "verified": True}, {"email": email, "primary": True, "verified": (box / "mode").read_text() != "unverified"}])
        else:
            self.answer({}, 404)

    def do_POST(self):
        form = dict(u.parse_qsl(self.rfile.read(int(self.headers["Content-Length"])).decode()))
        mode, asked = (box / "mode").read_text(), codes.pop(form.get("code"), None)
        if mode == "slow":
            time.sleep(6)
        if mode == "garbage":
            return self.answer(b"<html>\xff\x00")
        proof = b64(hashlib.sha256(form.get("code_verifier", "").encode()).digest())
        if not asked or form["client_secret"] != "app secret&" or form["redirect_uri"] != asked["redirect_uri"] or proof != asked["code_challenge"]:
            return self.answer({"error": "bad_verification_code"})
        number, email = (box / "who").read_text().split()
        nonce = "other" if mode == "wrong-nonce" else asked.get("nonce")
        claims = {"iss": me, "aud": "app-id", "exp": int(time.time()) + 60, "nonce": nonce, "sub": number, "email": email, "email_verified": mode != "unverified"}
        self.answer({"access_token": "key-1", "id_token": ".".join(["e30", b64(json.dumps(claims).encode()), "sig"])})


context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(sys.argv[3], sys.argv[4])
server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Service)
server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
(box / "ready").touch()
server.serve_forever()
