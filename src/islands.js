// Kakuzu islands runtime (Phase 5, JS-first narrow scope).
// Wires up inert server-rendered islands. Pages without islands
// should not include this script: it is opt-in per page.
document.querySelectorAll('[data-kakuzu-island="counter"]').forEach(function (root) {
  var value = root.querySelector("[data-counter-value]");
  if (!value) return;
  root.querySelectorAll("[data-counter-delta]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var delta = parseInt(btn.getAttribute("data-counter-delta"), 10) || 0;
      var current = parseInt(value.textContent, 10) || 0;
      value.textContent = String(current + delta);
    });
  });
});
