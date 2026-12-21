<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import PanelSection from '../ui/PanelSection.svelte';
	import type { PlannedFeature } from './planned.ts';

	interface Props {
		features: readonly PlannedFeature[];
	}

	let { features }: Props = $props();
</script>

{#if features.length > 0}
	<PanelSection title={m.studio_planned_title()} quiet open={false} badge={features.length}>
		<ul class="features">
			{#each features as feature (feature.title)}
				<li>
					<span class="title">{feature.title}</span>
					<span class="reason">{feature.reason}</span>
				</li>
			{/each}
		</ul>
	</PanelSection>
{/if}

<style>
	.features {
		display: grid;
		gap: var(--studio-gap-4);
		margin: 0;
		padding: 0;
		list-style: none;
	}

	li {
		display: grid;
		gap: var(--studio-gap-1);
	}

	.title {
		color: var(--studio-text-muted);
	}

	.reason {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
