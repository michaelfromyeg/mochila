for (const button of document.querySelectorAll(".copy button")) {
  button.addEventListener("click", async () => {
    await navigator.clipboard.writeText(button.previousElementSibling.textContent);
    button.textContent = "Copied";
    setTimeout(() => (button.textContent = "Copy"), 1500);
  });
}

const stalls = [...document.querySelectorAll(".stall")];
const articles = [...document.querySelectorAll(".got article")];
const show = (index) => {
  stalls.forEach((stall, i) => stall.setAttribute("aria-pressed", i === index));
  articles.forEach((article, i) => (article.hidden = i !== index));
};
stalls.forEach((stall, i) => stall.addEventListener("click", () => show(i)));
show(1);

// The cover starts on the first horse and is thrown down the line, staying on each.
const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
const flying = document.querySelector(".flying");
const again = document.querySelector(".throw");
const saddle = (stall) => {
  const cover = stall.querySelector(".cover").getBoundingClientRect();
  const herd = flying.parentElement.getBoundingClientRect();
  return { x: cover.x + cover.width / 2 - herd.x, y: cover.y + cover.height / 2 - herd.y };
};
const ride = async () => {
  again.disabled = true;
  stalls.forEach((stall, i) => stall.classList.toggle("on", i === 0));
  await new Promise((done) => setTimeout(done, 500));
  flying.removeAttribute("hidden");
  flying.style.width = `${(stalls[0].querySelector(".horse").getBoundingClientRect().width * 24) / 126}px`;
  for (let i = 1; i < stalls.length; i++) {
    const from = saddle(stalls[i - 1]);
    const to = saddle(stalls[i]);
    const at = ({ x, y }, turn) => `translate(${x}px, ${y}px) translate(-50%, -50%) rotate(${turn}deg)`;
    const top = { x: (from.x + to.x) / 2, y: Math.min(from.y, to.y) - 62 };
    await flying.animate(
      [
        { transform: at(from, 0), easing: "ease-out" },
        { transform: at(top, 180), easing: "ease-in" },
        { transform: at(to, 360) },
      ],
      { duration: 340 },
    ).finished;
    stalls[i].classList.add("on");
    stalls[i].querySelector(".horse").animate(
      [{ transform: "scaleY(1)" }, { transform: "scaleY(0.9)" }, { transform: "scaleY(1)" }],
      { duration: 220, easing: "ease-out" },
    );
  }
  flying.setAttribute("hidden", "");
  again.disabled = false;
};
if (!still) {
  again.hidden = false;
  again.addEventListener("click", ride);
  ride();
}

// The recording plays while it's on screen, for anyone who hasn't asked for less motion.
const video = document.querySelector("video");
if (!still) {
  new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting) video.play().catch(() => {});
    else video.pause();
  }, { threshold: 0.4 }).observe(video);
}
