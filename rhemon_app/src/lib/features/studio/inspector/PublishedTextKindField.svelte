<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { describeTextKind } from '#lib/features/articles/text-kind.ts';
	import type { PublishedTextKind } from '../session/published-text-kind.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import ChangeTextKindDialog from './ChangeTextKindDialog.svelte';

	interface Props {
		published: PublishedTextKind;
	}

	let { published }: Props = $props();

	let changing = $state(false);
</script>

<FieldRow label={m.studio_publish_field_text_kind()}>
	<div class="value">
		<span>{describeTextKind(published.textKind)}</span>
		<ActionButton
			aria-label={m.studio_inspector_change_text_kind()}
			onclick={() => (changing = true)}
		>
			{m.studio_inspector_change()}
		</ActionButton>
	</div>
</FieldRow>

{#if changing}
	<ChangeTextKindDialog {published} onclose={() => (changing = false)} />
{/if}

<style>
	.value {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--studio-gap-3);
	}

	span {
		min-inline-size: 0;
		overflow-wrap: anywhere;
	}
</style>
