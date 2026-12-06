import type { ProviderId, ProviderOption } from "../lib/types";

/**
 * Compact provider dropdown (Setup step 1 and Settings › ตั้งค่า Provider).
 * Shows one select + the selected provider's summary underneath.
 */
export function ProviderPicker({
  providers,
  selected,
  onSelect,
}: {
  providers: ProviderOption[];
  selected: ProviderId;
  onSelect: (id: ProviderId) => void;
}) {
  const current = providers.find((p) => p.id === selected) ?? providers[0];

  return (
    <div className="field" style={{ marginBottom: 0 }}>
      <label htmlFor="provider-select">Provider</label>
      <select
        id="provider-select"
        className="select"
        aria-label="เลือก Provider"
        value={selected}
        onChange={(e) => onSelect(e.target.value as ProviderId)}
        style={{ minHeight: 44, borderRadius: 12, cursor: "pointer" }}
      >
        {providers.map((p) => (
          <option key={p.id} value={p.id}>
            {p.name}
          </option>
        ))}
      </select>
      {current && (
        <span className="field-hint" style={{ display: "block", marginTop: 8, lineHeight: 1.5 }}>
          {current.summary}
        </span>
      )}
    </div>
  );
}
