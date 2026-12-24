export function Waveform({ levels }: { levels: number[] }) {
  return (
    <div aria-hidden="true" className="flex h-7 min-w-0 grow items-center justify-between overflow-hidden">
      {levels.map((level, index) => (
        <span
          key={index}
          className="h-full w-[3px] shrink-0 rounded-[1px] bg-green-light"
          style={{ transform: `scaleY(${Math.max(0.12, level)})` }}
        />
      ))}
    </div>
  );
}
