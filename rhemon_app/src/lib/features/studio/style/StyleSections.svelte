<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { acceptsStyleGroup, type StyleGroup } from '#lib/features/documents/node-style.ts';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import BackgroundSection from './BackgroundSection.svelte';
	import BorderSection from './BorderSection.svelte';
	import ShadowSection from './ShadowSection.svelte';
	import SpacingSection from './SpacingSection.svelte';
	import TypographySection from './TypographySection.svelte';

	interface Props {
		ids: readonly NodeId[];
	}

	let { ids }: Props = $props();

	const { editor } = getStudioSession();

	function accepts(group: StyleGroup): boolean {
		return ids.every((id) => acceptsStyleGroup(editor.document.nodes[id], group));
	}
</script>

{#if accepts('typography')}
	<TypographySection {ids} />
{/if}
{#if accepts('background')}
	<BackgroundSection {ids} />
{/if}
{#if accepts('border')}
	<BorderSection {ids} />
{/if}
<SpacingSection {ids} />
{#if accepts('shadows')}
	<ShadowSection {ids} />
{/if}
