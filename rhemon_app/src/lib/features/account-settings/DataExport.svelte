<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Button from '#lib/components/ui/Button.svelte';
	import FormAlert from '#lib/features/auth/FormAlert.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { loadAccountExport, saveExportFile } from './data-export.ts';
	import { describeSettingsFailure } from './failures.ts';
	import StatusMessage from './StatusMessage.svelte';

	interface Props {
		username: string;
	}

	let { username }: Props = $props();

	let preparing = $state(false);
	let failure = $state<string | null>(null);
	let announcement = $state<string | null>(null);

	async function download() {
		if (preparing) return;
		preparing = true;
		failure = null;
		announcement = null;
		const result = await loadAccountExport();
		preparing = false;
		if (!result.ok) {
			failure = describeSettingsFailure(result.failure);
			return;
		}
		saveExportFile(result.value, username);
		announcement = m.settings_export_done();
	}
</script>

<section aria-labelledby="data-export-title">
	<h3 id="data-export-title">{m.settings_export_title()}</h3>
	<p>{m.settings_export_description()}</p>
	<p class="muted">{m.settings_export_scope()}</p>
	{#if failure}
		<FormAlert title={m.settings_export_failed()} message={failure} />
	{/if}
	<StatusMessage message={announcement} />
	<Button pending={preparing} onclick={download}>
		{preparing ? m.settings_export_preparing() : m.settings_export_download()}
	</Button>
</section>

<style>
	section {
		display: grid;
		gap: var(--space-2);
		justify-items: start;
		padding-block-start: var(--space-3);
		border-block-start: var(--border-width-thin) solid var(--color-border);
	}

	section > :global(:last-child) {
		margin-block-start: var(--space-2);
	}

	h3 {
		font-size: var(--font-size-md);
		font-weight: var(--font-weight-semibold);
	}

	p {
		font-size: var(--font-size-sm);
	}

	.muted {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
	}
</style>
