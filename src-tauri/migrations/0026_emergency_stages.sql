-- Phase 8, step 2: the six-stage arc of an emergency (user decision
-- 2026-11-21; docs/integration-ecology-network.md, report 8):
--   preparedness (no emergency) → event (it hits) → acute → recovery →
--   rebuilding → adaptation (the after-action review, when it ends).
-- Emergency mode records when each stage began; on ending, the list is kept
-- with the stress event: a JSON list of [stage, UTC time].
ALTER TABLE stress_event ADD COLUMN stages TEXT NOT NULL DEFAULT '[]';
