<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { RedactionResult } from './api.ts';
	import OpenCopiesNotice from './OpenCopiesNotice.svelte';
	import RegisterStatus from './RegisterStatus.svelte';
	import { listResultEffects } from './result-effects.ts';

	interface Props {
		result: RedactionResult;
		caseReference: string;
	}

	let { result, caseReference }: Props = $props();

	const effects = $derived(listResultEffects(result));
</script>

<Notice tone="success" title={m.console_redaction_done_title()}>
	{m.console_redaction_done_text({ reference: caseReference })}
</Notice>

{#if effects.length > 0}
	<ul class="effects">
		{#each effects as effect (effect)}
			<li>{effect}</li>
		{/each}
	</ul>
{/if}

<RegisterStatus status={result.register} />

<OpenCopiesNotice copies={result.openCopies} />

<p>
	<a href={resolve('/console/redactions')}>{m.console_redaction_back_to_list()}</a>
</p>

<style>
	.effects {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-5);
	}
</style>
