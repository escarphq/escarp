<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveSubjectIcon } from './subjects.ts';

	interface Props {
		subject: string;
	}

	let { subject }: Props = $props();

	const SubjectIcon = $derived(resolveSubjectIcon(subject));
</script>

<p class="subject-label">
	<SubjectIcon class="subject-icon" aria-hidden="true" />
	{subject}
</p>

<style>
	.subject-label {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-medium);
	}

	.subject-label :global(.subject-icon) {
		flex: none;
		inline-size: var(--size-icon);
		block-size: var(--size-icon);
		color: var(--color-brand-text);
	}
</style>
