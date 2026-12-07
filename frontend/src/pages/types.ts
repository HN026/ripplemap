import type { Catalog, EvidenceView, Run } from "../types";
import type { SelectionValue } from "../Selection";

export interface PageProps {
  catalog: Catalog;
  selection: SelectionValue;
  setSelection: (v: SelectionValue) => void;
  inspect: (v: EvidenceView) => void;
  openRun: (id: number, run?: Run) => void;
}
