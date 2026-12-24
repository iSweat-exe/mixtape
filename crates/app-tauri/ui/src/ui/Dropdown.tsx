// A choice in a list, drawn like the rest of the application.
import { Icon, type IconName } from "./Icon";
import { Menu } from "./Menu";

export interface Choice {
  value: string;
  label: string;
  icon?: IconName;
  picture?: string;
  note?: string;
}

/** The button shows the chosen line; the list opens as wide as the button. */
export function Dropdown({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: Choice[];
  onChange: (value: string) => void;
}) {
  const chosen = options.find((option) => option.value === value);
  return (
    <Menu
      label={label}
      trigger={
        <>
          {chosen?.picture ? (
            <img className="flag" src={chosen.picture} alt="" />
          ) : (
            chosen?.icon && <Icon name={chosen.icon} />
          )}
          <span>{chosen?.label ?? value}</span>
          {chosen?.note && <small>{chosen.note}</small>}
          <Icon name="down" />
        </>
      }
      items={options.map((option) => ({
        ...option,
        checked: option.value === value,
        run: () => onChange(option.value),
      }))}
    />
  );
}
