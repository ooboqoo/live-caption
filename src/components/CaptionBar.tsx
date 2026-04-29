import { useEffect, useRef } from "react";

export type CaptionEntry = {
  id: number;
  transcription: string;
  translation?: string;
  isFinal: boolean;
  apiConfirmed: boolean;
};

type Props = {
  entries: CaptionEntry[];
  translationEnabled: boolean;
  translationOnly: boolean;
};

export function CaptionBar({ entries, translationEnabled, translationOnly }: Props) {
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
  }, [entries]);

  return (
    <div className="caption-bar" ref={containerRef}>
      {entries.map((entry) => {
        if (translationOnly && !entry.translation) return null;

        return (
          <div key={entry.id} className="caption-entry">
            {translationOnly ? (
              <div className={`caption-line caption-line-transcription${entry.isFinal ? "" : " caption-line-interim"}`}>
                {entry.translation}
              </div>
            ) : (
              <>
                {entry.transcription && (
                  <div
                    className={`caption-line caption-line-transcription${entry.isFinal ? "" : " caption-line-interim"}`}
                  >
                    {entry.transcription}
                  </div>
                )}
                {translationEnabled && entry.translation && (
                  <div className="caption-line caption-line-translation">
                    {entry.translation}
                  </div>
                )}
              </>
            )}
          </div>
        );
      })}
    </div>
  );
}
