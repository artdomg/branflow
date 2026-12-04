import React, { useEffect, useRef } from "react";

/**
 * Full-bleed studio acoustic wave field behind the midnight hero canvas.
 * Honors prefers-reduced-motion by rendering a crisp static harmonic frame.
 */
export const AcousticCanvas: React.FC = () => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const reducedMotion = window.matchMedia(
      "(prefers-reduced-motion: reduce)"
    ).matches;

    let animId = 0;
    let width = 0;
    let height = 0;
    let dpr = 1;
    let pointerX = 0.5;
    let pointerY = 0.38;

    const resize = () => {
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = canvas.clientWidth || window.innerWidth;
      height = canvas.clientHeight || 820;
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };

    const draw = (timeSec: number) => {
      ctx.clearRect(0, 0, width, height);

      // Subtle architectural cobalt horizon glow
      const glowX = width * (0.35 + pointerX * 0.3);
      const glowY = height * 0.24;
      const grad = ctx.createRadialGradient(
        glowX,
        glowY,
        20,
        glowX,
        glowY,
        Math.max(width * 0.58, 520)
      );
      grad.addColorStop(0, "rgba(37, 99, 235, 0.24)");
      grad.addColorStop(0.45, "rgba(14, 165, 233, 0.09)");
      grad.addColorStop(1, "rgba(9, 13, 22, 0)");
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, width, height);

      // Layered precision harmonic lines representing dual-channel audio signal
      const lines = [
        { amp: 28, freq: 0.0052, speed: 0.55, yFrac: 0.44, color: "rgba(96, 165, 250, 0.22)", lw: 1.4 },
        { amp: 20, freq: 0.0074, speed: -0.42, yFrac: 0.48, color: "rgba(56, 189, 248, 0.16)", lw: 1.1 },
        { amp: 36, freq: 0.0038, speed: 0.32, yFrac: 0.52, color: "rgba(37, 99, 235, 0.18)", lw: 1.2 },
        { amp: 14, freq: 0.0095, speed: 0.65, yFrac: 0.46, color: "rgba(248, 250, 252, 0.07)", lw: 1.0 },
      ];

      for (const line of lines) {
        ctx.beginPath();
        ctx.strokeStyle = line.color;
        ctx.lineWidth = line.lw;
        const baseY = height * line.yFrac + (pointerY - 0.4) * 18;
        const step = width > 900 ? 10 : 14;
        for (let x = 0; x <= width; x += step) {
          const norm = x / width;
          const envelope = Math.sin(norm * Math.PI);
          const wave =
            Math.sin(x * line.freq + timeSec * line.speed) * 0.65 +
            Math.sin(x * line.freq * 1.9 - timeSec * line.speed * 0.7) * 0.35;
          const y = baseY + wave * line.amp * envelope;
          if (x === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }
    };

    const onMove = (e: PointerEvent) => {
      if (width > 0 && height > 0) {
        pointerX = e.clientX / width;
        pointerY = Math.min(1, e.clientY / height);
      }
    };

    resize();
    window.addEventListener("resize", resize);
    if (!reducedMotion) {
      window.addEventListener("pointermove", onMove, { passive: true });
      const started = performance.now();
      const loop = (now: number) => {
        draw((now - started) / 1000);
        animId = window.requestAnimationFrame(loop);
      };
      animId = window.requestAnimationFrame(loop);
    } else {
      draw(1.8);
    }

    return () => {
      window.removeEventListener("resize", resize);
      window.removeEventListener("pointermove", onMove);
      if (animId) window.cancelAnimationFrame(animId);
    };
  }, []);

  return (
    <canvas
      ref={canvasRef}
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 h-full w-full"
    />
  );
};
