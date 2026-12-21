<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import type { Diagnostic } from '../checks/diagnostics.ts';
	import { NO_ISSUES_ICON, SEVERITY_ICONS, SEVERITY_LABELS } from '../checks/severity.ts';
	import { describeNode } from '../elements/registry.ts';
	import { BREAKPOINT_LABELS, getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import { listSelectionIssues } from './issues.ts';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const session = getStudioSession();
	const { editor } = session;

	const NoIssuesIcon = NO_ISSUES_ICON;

	const issues = $derived(listSelectionIssues(session.check(editor.document), ids));

	function describeLocation(issue: Diagnostic): string {
		const node = issue.nodeId === undefined ? undefined : editor.document.nodes[issue.nodeId];
		const element = ids.length > 1 && node ? describeNode(node, editor.document) : undefined;
		const breakpoint = issue.breakpoint ? BREAKPOINT_LABELS[issue.breakpoint] : undefined;
		return [element, breakpoint].filter(Boolean).join(' · ');
	}
</script>

<PanelSection title={m.studio_issues_title()} badge={issues.length > 0 ? issues.length : undefined}>
	{#if issues.length === 0}
		<p class="clear">
			<NoIssuesIcon class="studio-icon" aria-hidden="true" />
			{m.studio_diagnostic_no_issues()}
		</p>
	{:else}
		<ul class="issues">
			{#each issues as issue (issue.id)}
				{@const Icon = SEVERITY_ICONS[issue.severity]}
				{@const location = describeLocation(issue)}
				<li class={['issue', issue.severity]}>
					<Icon class="studio-icon" aria-hidden="true" />
					<p class="message">
						<span class="visually-hidden">{SEVERITY_LABELS[issue.severity]}:</span>
						{issue.message}
						{#if location}
							<span class="location">{location}</span>
						{/if}
					</p>
					{#if issue.fix}
						<ActionButton onclick={issue.fix.run}>{issue.fix.label}</ActionButton>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</PanelSection>

<style>
	.clear {
		display: flex;
		align-items: center;
		gap: var(--studio-gap-3);
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}

	.clear :global(.studio-icon),
	.issue > :global(button) {
		grid-column: 2;
		justify-self: start;
	}

	.issue :global(.studio-icon) {
		inline-size: var(--studio-icon-size-sm);
		block-size: var(--studio-icon-size-sm);
	}

	.issues {
		display: grid;
		gap: var(--studio-gap-3);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	.issue {
		display: grid;
		grid-template-columns: var(--studio-icon-size-sm) minmax(0, 1fr);
		align-items: start;
		gap: var(--studio-gap-3);
	}

	.issue :global(.studio-icon) {
		margin-block-start: var(--studio-gap-1);
	}

	.error :global(.studio-icon) {
		color: var(--studio-danger);
	}

	.warning :global(.studio-icon) {
		color: var(--studio-warning);
	}

	.info :global(.studio-icon) {
		color: var(--studio-info);
	}

	.message {
		color: var(--studio-text);
		line-height: var(--line-height-snug);
	}

	.location {
		display: block;
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
	}
</style>
