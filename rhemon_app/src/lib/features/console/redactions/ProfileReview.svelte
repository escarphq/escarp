<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { ProfileDryRun } from './api.ts';
	import MediaChoices from './MediaChoices.svelte';
	import OpenCopiesNotice from './OpenCopiesNotice.svelte';
	import type { ProfileTargets } from './request.ts';
	import SelectedElements from './SelectedElements.svelte';
	import StepSection from './StepSection.svelte';
	import type { ProfileSubject } from './subject.ts';

	interface Props {
		effect: ProfileDryRun;
		targets: ProfileTargets;
		subject: ProfileSubject;
	}

	let { effect, targets, subject }: Props = $props();

	const language = $derived(
		subject.document.status === 'published' ? subject.document.language : ''
	);
	const { profile, selection } = $derived(subject);
</script>

<StepSection title={m.console_redaction_effect_title()}>
	<ul class="effects">
		{#if effect.document?.redacted}
			<li>
				{targets.elements === 'all'
					? m.console_redaction_effect_profile_everything()
					: m.console_redaction_effect_profile_elements({ count: selection.elements.size })}
			</li>
		{/if}
		{#if effect.withdrawDocument}
			<li>{m.console_redaction_effect_profile_withdrawn()}</li>
		{/if}
		{#if effect.displayName}
			<li>{m.console_redaction_effect_profile_name({ username: profile.username })}</li>
		{/if}
		{#if effect.biography}
			<li>{m.console_redaction_effect_profile_biography()}</li>
		{/if}
		{#if effect.impliedSources.length > 0}
			<li>{m.console_redaction_effect_sources({ count: effect.impliedSources.length })}</li>
		{/if}
		{#if effect.drafts.drafts > 0}
			<li>{m.console_redaction_effect_drafts({ count: effect.drafts.drafts })}</li>
		{/if}
		{#if effect.drafts.unparseable > 0}
			<li>
				{m.console_redaction_effect_unparseable_drafts({ count: effect.drafts.unparseable })}
			</li>
		{/if}
	</ul>
	{#if Array.isArray(targets.elements)}
		<SelectedElements elements={selection.elements} {language} />
	{/if}
</StepSection>

<div class="notices">
	{#if effect.document?.redacted && effect.document.visibility === 'private'}
		<Notice title={m.console_redaction_profile_private_title()}>
			{m.console_redaction_profile_private_text()}
		</Notice>
	{/if}
	{#if effect.displayName || effect.biography || effect.withdrawDocument}
		<Notice title={m.console_redaction_profile_not_binding_title()}>
			{m.console_redaction_profile_not_binding_text()}
		</Notice>
	{/if}
	{#if effect.mediaIds.length > 0}
		<Notice title={m.console_redaction_media_stays_title({ count: effect.mediaIds.length })}>
			<p>{m.console_redaction_profile_media_text()}</p>
			<MediaChoices mediaIds={effect.mediaIds} />
		</Notice>
	{/if}
	<OpenCopiesNotice copies={effect.openCopies} />
</div>

<style>
	.effects {
		display: grid;
		gap: var(--space-2);
		margin: 0;
		padding-inline-start: var(--space-5);
	}

	.notices {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-3);
	}
</style>
