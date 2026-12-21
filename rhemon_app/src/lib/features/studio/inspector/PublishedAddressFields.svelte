<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { resolveArticlePath } from '#lib/features/articles/address.ts';
	import { describeLanguage } from '../drafts/languages.ts';
	import type { PublishedAddress } from '../session/published-address.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import ChangeAddressDialog from './ChangeAddressDialog.svelte';
	import ChangeLanguageDialog from './ChangeLanguageDialog.svelte';

	interface Props {
		address: PublishedAddress;
	}

	let { address }: Props = $props();

	let changing = $state<'language' | 'address' | undefined>();

	function close() {
		changing = undefined;
	}
</script>

<FieldRow label={m.studio_publish_field_language()}>
	<div class="value">
		<span>{describeLanguage(address.language)}</span>
		<ActionButton
			aria-label={m.studio_inspector_change_language()}
			onclick={() => (changing = 'language')}
		>
			{m.studio_inspector_change()}
		</ActionButton>
	</div>
</FieldRow>
<FieldRow label={m.studio_publish_field_address()}>
	<div class="value">
		<span>{resolveArticlePath(address)}</span>
		{#if address.hasLanguage}
			<ActionButton
				aria-label={m.studio_inspector_change_address()}
				onclick={() => (changing = 'address')}
			>
				{m.studio_inspector_change()}
			</ActionButton>
		{/if}
	</div>
</FieldRow>
{#if !address.hasLanguage}
	<p class="note">{m.studio_inspector_set_language_first()}</p>
{/if}

{#if changing === 'language'}
	<ChangeLanguageDialog {address} onclose={close} />
{:else if changing === 'address'}
	<ChangeAddressDialog {address} onclose={close} />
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

	.note {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}
</style>
