<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { PreviewParagraph } from './types.ts';

	interface Props {
		paragraph: PreviewParagraph;
		citationNumbers: Readonly<Record<string, number>>;
	}

	let { paragraph, citationNumbers }: Props = $props();
</script>

<p>
	{paragraph.text}{#if paragraph.citations?.length}&#8288;<span class="citations">
			{#each paragraph.citations as referenceId (referenceId)}<sup>
					<a href="#reference-{referenceId}" aria-label="Reference {citationNumbers[referenceId]}">
						[{citationNumbers[referenceId]}]
					</a>
				</sup>{/each}
		</span>{/if}
</p>

<style>
	.citations {
		white-space: nowrap;
	}

	sup {
		line-height: 0;
	}

	sup a {
		margin-inline-start: 0.1em;
		font-family: var(--font-family-sans);
		font-size: var(--font-size-xs);
		text-decoration: none;
	}

	sup a:hover {
		text-decoration: underline;
	}
</style>
