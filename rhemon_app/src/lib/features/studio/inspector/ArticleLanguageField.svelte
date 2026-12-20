<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { describeLanguage } from '../drafts/languages.ts';
	import type { PublishedLanguage } from '../session/published-language.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import FieldRow from '../ui/FieldRow.svelte';
	import ChangeLanguageDialog from './ChangeLanguageDialog.svelte';

	interface Props {
		language: PublishedLanguage;
	}

	let { language }: Props = $props();

	let changing = $state(false);
</script>

<FieldRow label="Language">
	<div class="language">
		<span>{describeLanguage(language.current)}</span>
		<ActionButton aria-label="Change language…" onclick={() => (changing = true)}>
			Change…
		</ActionButton>
	</div>
</FieldRow>

{#if changing}
	<ChangeLanguageDialog {language} onclose={() => (changing = false)} />
{/if}

<style>
	.language {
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
