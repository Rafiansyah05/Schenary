import type { StaticImageData } from "next/image";
import type { ComponentProps } from "react";

type Props = Omit<ComponentProps<"img">, "src" | "width" | "height" | "alt"> & {
  image: StaticImageData;
  alt: string;
};

export function Logo({ image: { src, width, height }, alt, ...props }: Props) {
  return <img src={src} width={width} height={height} alt={alt} {...props} />;
}
