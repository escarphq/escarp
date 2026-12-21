<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { formatRevisionTimestamp } from '#lib/features/articles/format.ts';
	import type {
		ProfileDocumentChange,
		ProfileDocumentVisibility
	} from '#lib/features/profiles/own-document.ts';
	import { describeFailure } from '../drafts/messages.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import ActionButton from '../ui/ActionButton.svelte';
	import PanelSection from '../ui/PanelSection.svelte';
	import PropertyList from '../ui/PropertyList.svelte';
	import DeleteProfileDialog from './DeleteProfileDialog.svelte';
	import type { ProfilePage } from './profile-page.svelte.ts';

	interface Props {
		page: ProfilePage;
	}

	const VISIBILITY_LABELS: Readonly<Record<ProfileDocumentVisibility, string>> = {
		public: m.studio_profile_visible_everyone(),
		private: m.studio_profile_visible_only_you()
	};

	let { page }: Props = $props();

	const session = getStudioSession();

	let busy = $state(false);
	let deleting = $state(false);
	let problem = $state<string | undefined>();

	const published = $derived(page.published);

	async function apply(request: () => Promise<ProfileDocumentChange>) {
		busy = true;
		const change = await request();
		problem = change.ok ? undefined : describeFailure(change.failure);
		busy = false;
	}

	function closeDeletion(deleted: boolean) {
		deleting = false;
		if (deleted && session.sync.draft === null && !session.sync.unsaved) session.reopen();
	}
</script>

<PanelSection title={m.studio_profile_published_page()}>
	{#if published}
		<PropertyList
			properties={[
				{
					label: m.studio_profile_field_published(),
					value: formatRevisionTimestamp(published.publishedAt)
				},
				{
					label: m.studio_profile_field_visible_to(),
					value: VISIBILITY_LABELS[published.visibility]
				}
			]}
		/>
		<div class="actions">
			{#if published.visibility === 'public'}
				<ActionButton
					disabled={busy}
					onclick={() => void apply(() => page.setVisibility('private'))}
				>
					{m.studio_profile_make_private()}
				</ActionButton>
			{:else}
				<ActionButton
					disabled={busy}
					onclick={() => void apply(() => page.setVisibility('public'))}
				>
					{m.studio_profile_make_public()}
				</ActionButton>
			{/if}
			<ActionButton disabled={busy} onclick={() => (deleting = true)}>
				{m.studio_profile_delete_ellipsis()}
			</ActionButton>
		</div>
		<p class="note">
			{m.studio_profile_affects_page_only()}
		</p>
	{:else}
		<p class="note">
			{m.studio_profile_not_published()}
		</p>
	{/if}
	{#if problem}
		<p class="problem" role="alert">{problem}</p>
	{/if}
</PanelSection>

{#if deleting}
	<DeleteProfileDialog {page} onclose={closeDeletion} />
{/if}

<style>
	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--studio-gap-3);
	}

	.note,
	.problem {
		color: var(--studio-text-subtle);
		font-size: var(--studio-font-size-sm);
		line-height: var(--line-height-snug);
	}

	.problem {
		color: var(--studio-danger);
	}
</style>
