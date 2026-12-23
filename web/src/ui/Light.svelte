<!-- Turns behind what is working right now; only its rim shows. Whatever holds it clips it. -->
<span class="light animate-orbit" aria-hidden="true"></span>

<style>
  /* Turning is cheap: nothing is painted again. */
  .light {
    position: absolute;
    top: 50%;
    left: -20px;
    width: calc(100% + 40px);
    aspect-ratio: 1;
    border-radius: 50%;
    background: conic-gradient(
      from 90deg,
      #33383e 0 38%,
      #3b8bff 52%,
      #8b72ff 64%,
      #ff5fa2 76%,
      #ff8a3d 88%,
      #33383e
    );
    translate: 0 -50%;
  }
</style>
