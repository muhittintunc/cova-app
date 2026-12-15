import type { MediaSnapshot } from "../../ipc/bindings/MediaSnapshot";
import { assetUrl } from "../../ipc/transport";
import { tintFrom } from "../../theme/themes";

interface Props {
  media: MediaSnapshot | null;
  size: number;
  radius?: number;
}

/**
 * Kapak görseli: Rust kapağı 256 px'e küçültüp önbelleğe yazar, burada `asset:`
 * adresine çevrilir. Yoksa (mock motor veya kapaksız oturum) paletten gradyan.
 */
export function Artwork({ media, size, radius = 8 }: Props) {
  const tint = tintFrom(media);
  const style = { width: size, height: size, borderRadius: radius };
  if (media?.artworkUrl) {
    return (
      <img
        src={assetUrl(media.artworkUrl)}
        alt=""
        style={style}
        className="shrink-0 object-cover"
      />
    );
  }
  return (
    <div
      aria-hidden
      className="shrink-0"
      style={{
        ...style,
        background: `linear-gradient(135deg, ${tint.primary}, ${tint.secondary})`,
      }}
    />
  );
}

/** Çalan medya göstergesi: kapağın baskın ve vurgu renklerinde üç çubuklu ekolayzer. */
export function Equalizer({ playing }: { playing: boolean }) {
  return (
    <div aria-hidden className="flex h-3.5 items-end gap-[2px]">
      {[0, 1, 2].map((i) => (
        <span
          key={i}
          className={`block w-[3px] rounded-full ${playing ? "eq-bar" : ""}`}
          style={{
            height: "100%",
            background: "linear-gradient(to top, var(--tint-a), var(--tint-b))",
            animationDelay: `${i * 0.18}s`,
            transform: playing ? undefined : "scaleY(0.35)",
          }}
        />
      ))}
    </div>
  );
}
