import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type {
  CrossTrackRelationshipRequest, ProjectSummary, RelationshipDiagnostic,
} from '../desktop/contracts';

type Options = {
  project: ProjectSummary | null;
  setProject: Dispatch<SetStateAction<ProjectSummary | null>>;
  targetTrackId: number | null;
  refreshHistory: () => void;
  setStatus: Dispatch<SetStateAction<string>>;
};

export function useRelationshipController(options: Options) {
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [diagnostics, setDiagnostics] = useState<RelationshipDiagnostic[]>([]);
  const [error, setError] = useState('');
  const [previewBars, setPreviewBars] = useState(4);
  const relationships = useMemo(() => options.project?.cross_track_relationships.filter(
    relationship => relationship.target_track_id === options.targetTrackId) ?? [],
  [options.project?.cross_track_relationships, options.targetTrackId]);
  const relationship = relationships.find(item => item.id === selectedId) ?? null;

  useEffect(() => {
    setSelectedId(current => relationships.some(item => item.id === current)
      ? current : (relationships[0]?.id ?? null));
    setDiagnostics([]); setError('');
  }, [relationships]);

  const select = (id: number | null) => { setSelectedId(id); setDiagnostics([]); setError(''); };
  const apply = async (request: CrossTrackRelationshipRequest) => {
    try {
      const summary = await invoke<ProjectSummary>('upsert_cross_track_relationship', {
        request: {
          relationshipId: request.relationship_id, name: request.name,
          sourceTrackIds: request.source_track_ids, targetTrackId: request.target_track_id,
          rule: request.rule, seedOffset: request.seed_offset, enabled: request.enabled,
        },
      });
      options.setProject(summary);
      const matching = summary.cross_track_relationships.filter(item =>
        item.target_track_id === request.target_track_id);
      setSelectedId(request.relationship_id ?? matching.at(-1)?.id ?? null);
      setDiagnostics([]); setError(''); options.refreshHistory();
      options.setStatus('cross-track relationship updated');
    } catch (caught) { setError(String(caught)); options.setStatus('relationship configuration error'); }
  };
  const preview = async () => {
    try {
      const result = await invoke<RelationshipDiagnostic[]>('preview_cross_track_relationships', {
        bars: previewBars,
      });
      setDiagnostics(result); setError('');
      options.setStatus(`cross-track decisions previewed across ${previewBars} bars`);
    } catch (caught) { setDiagnostics([]); setError(String(caught)); options.setStatus('relationship preview error'); }
  };
  return { relationships, relationship, selectedId, diagnostics, error, previewBars, setPreviewBars,
    select, apply, preview };
}