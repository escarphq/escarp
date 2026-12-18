<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolveHelpEntryPath } from './links.ts';
	import { HELP_MESSAGES } from './messages.ts';
	import type { HelpEntry } from './types.ts';

	interface Props {
		entry: HelpEntry;
	}

	let { entry }: Props = $props();
</script>

<a href={resolveHelpEntryPath(entry)}>{entry.title}</a>
{#if entry.draft}
	<span class="draft">{HELP_MESSAGES.policies.draft}</span>
{/if}

<style>
	a {
		text-decoration: none;
		overflow-wrap: anywhere;
	}

	a:hover {
		text-decoration: underline;
	}

	.draft {
		margin-inline-start: var(--space-1);
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-sm);
		color: var(--color-text-muted);
		font-size: var(--font-size-xs);
		font-weight: var(--font-weight-medium);
		white-space: nowrap;
	}
</style>
