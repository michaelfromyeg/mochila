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

// The recording plays while it's on screen, for anyone who hasn't asked for less motion.
const video = document.querySelector("video");
if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
  new IntersectionObserver(([entry]) => {
    if (entry.isIntersecting) video.play().catch(() => {});
    else video.pause();
  }, { threshold: 0.4 }).observe(video);
}
