for (const button of document.querySelectorAll(".copy button")) {
  button.addEventListener("click", async () => {
    await navigator.clipboard.writeText(button.previousElementSibling.textContent);
    button.textContent = "Copied";
    setTimeout(() => (button.textContent = "Copy"), 1500);
  });
}

const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
const got = document.querySelector(".got");
const tabs = [...got.querySelectorAll(".tabs button")];
const articles = [...got.querySelectorAll("article")];
const show = (index) => {
  tabs.forEach((tab, i) => tab.setAttribute("aria-pressed", i === index));
  articles.forEach((article, i) => article.classList.toggle("shown", i === index));
};
// The first agent is where the example setup came from, so start on the next one.
const start = 1;
got.classList.add("ready");
show(start);

// Steps through every agent once. The progress line's CSS animation is the timer, so
// pausing it on hover pauses the steps too. Picking an agent stops it.
tabs.forEach((tab, i) => {
  tab.addEventListener("click", () => {
    got.classList.remove("playing");
    show(i);
  });
  tab.addEventListener("animationend", () => {
    const next = (i + 1) % tabs.length;
    if (next === start) got.classList.remove("playing");
    show(next);
  });
});
if (!still) {
  new IntersectionObserver(([entry], observer) => {
    if (!entry.isIntersecting) return;
    got.classList.add("playing");
    observer.disconnect();
  }, { threshold: 0.5 }).observe(got.querySelector(".tabs"));
}

// The recording plays while it's on screen, for anyone who hasn't asked for less motion.
const video = document.querySelector("video");
if (!still) {
  new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting) video.play().catch(() => {});
    else video.pause();
  }, { threshold: 0.4 }).observe(video);
}
