type Props<T extends string | number> = {
  legend: string;
  name: string;
  options: readonly { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
  hint?: string;
};

export function ChoiceChips<T extends string | number>({ legend, name, options, value, onChange, hint }: Props<T>) {
  return (
    <fieldset>
      <legend className="mb-1.5 text-[13px] text-ink-2">{legend}</legend>
      <div className={`grid gap-1.5 ${options.length === 2 ? "grid-cols-2" : "grid-cols-3"}`}>
        {options.map((option) => (
          <label key={option.value} className="chip px-1 text-center leading-tight">
            <input
              type="radio"
              name={name}
              className="sr-only"
              checked={option.value === value}
              onChange={() => onChange(option.value)}
            />
            {option.label}
          </label>
        ))}
      </div>
      {hint && <p className="mt-1.5 text-[13px] text-ink-2">{hint}</p>}
    </fieldset>
  );
}
