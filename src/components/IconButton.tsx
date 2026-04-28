type Props = {
  icon: "settings" | "play" | "stop" | "close";
  onClick: () => void;
  title?: string;
  size?: "small" | "large";
};

const icons: Record<string, string> = {
  settings: "⚙",
  play: "▶",
  stop: "⏹",
  close: "✕",
};

export function IconButton({ icon, onClick, title, size = "small" }: Props) {
  return (
    <button className={`icon-button icon-button-${size}`} onClick={onClick} title={title}>
      {icons[icon]}
    </button>
  );
}
