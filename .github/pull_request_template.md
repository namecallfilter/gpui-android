## Intent / Linked Issue

- Closes #<!-- issue number, or briefly state why this change exists -->
<!-- If stacked on another PR, add: Stacked on #<pr-number> -->

## Risk Tier

- [ ] **Low** (docs, test-only, or routine Material component wrapper)
- [ ] **Medium** (layout, wire, non-lifecycle host/engine changes)
- [ ] **High** (core reconciler, JNI, Android lifecycle, concurrency, CI/release)

## Verification & Evidence

- [ ] `bash .github/scripts/rust-checks.sh`
- [ ] `bash .github/scripts/host-checks.sh`
- [ ] Local emulator / targeted tests (paste command & result if applicable)

## Left as is / Rejected alternatives

- <!-- 1-line notes for declined review nits or alternatives considered, or "None" -->

## How to revert

- Revert this merge commit (`git revert -m 1 <sha>`).<!-- Note any follow-up if schema/CI/ruleset changes are involved -->
