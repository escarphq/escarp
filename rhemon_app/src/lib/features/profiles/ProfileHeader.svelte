<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import ImageCreditText from '#lib/features/articles/ImageCreditText.svelte';
	import NameWithBadges from '#lib/features/badges/NameWithBadges.svelte';
	import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PublicProfile } from './api.ts';
	import Avatar from './Avatar.svelte';
	import BotDetails from './BotDetails.svelte';

	interface Props {
		profile: PublicProfile;
		introducesDocument?: boolean;
		actions?: Snippet;
	}

	let { profile, introducesDocument = false, actions }: Props = $props();

	const createdAt = $derived(profile.bot?.createdAt ?? profile.registeredAt);

	const registrationFormat = localizedDateTimeFormat({
		month: 'long',
		year: 'numeric',
		timeZone: 'UTC'
	});
</script>

<header class="profile-header">
	<Avatar
		defaultColor={profile.defaultAvatarColor}
		variants={profile.avatar?.variants ?? []}
		size="large"
	/>
	<div class="identity">
		<svelte:element this={introducesDocument ? 'p' : 'h1'} class="name">
			<NameWithBadges name={profile.displayName} badges={profile.badges} />
		</svelte:element>
		<p class="username"><bdi>@{profile.username}</bdi></p>
	</div>
	{#if profile.biography}
		<p class="biography" lang="" dir="auto">{profile.biography}</p>
	{/if}
	{#if profile.bot?.description}
		<p class="biography" lang="" dir="auto">{profile.bot.description}</p>
	{/if}
	<div class="facts">
		{#if profile.bot}
			<BotDetails bot={profile.bot} />
		{/if}
		<p>
			{#if profile.bot}
				{m.profile_bot_created({ date: registrationFormat().format(new Date(createdAt)) })}
			{:else}
				{m.profile_joined({ date: registrationFormat().format(new Date(createdAt)) })}
			{/if}
		</p>
		{#if profile.avatar}
			<p class="credit">
				{m.profile_avatar_credit()}
				<ImageCreditText credit={profile.avatar.credit} />
			</p>
		{/if}
	</div>
	{#if actions}
		<div class="actions">{@render actions()}</div>
	{/if}
</header>

<style>
	.profile-header {
		--size-profile-header-avatar: 6.5rem;
		--measure-profile-biography: 48ch;

		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-3);
		padding-block: var(--space-3) var(--space-2);
		text-align: center;
	}

	.identity {
		display: grid;
		justify-items: center;
		gap: var(--space-1);
		max-inline-size: 100%;
		margin-block-start: var(--space-1);
	}

	.name {
		font-size: var(--font-size-page-title);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
		text-wrap: balance;
	}

	.name :global(.name-with-badges) {
		justify-content: center;
	}

	.name :global(.badges) {
		font-size: var(--font-size-md);
		letter-spacing: normal;
	}

	.username {
		color: var(--color-text-muted);
		font-size: var(--font-size-md);
		overflow-wrap: anywhere;
	}

	.biography {
		max-inline-size: min(100%, var(--measure-profile-biography));
		font-family: var(--font-family-reading);
		font-size: var(--font-size-reading);
		line-height: var(--line-height-normal);
		white-space: pre-line;
		overflow-wrap: anywhere;
		text-wrap: pretty;
	}

	.facts {
		display: grid;
		justify-items: center;
		gap: var(--space-1);
		max-inline-size: min(100%, var(--measure-profile-biography));
		color: var(--color-text-muted);
		font-size: var(--font-size-meta);
		line-height: var(--line-height-snug);
		overflow-wrap: anywhere;
	}

	.actions {
		font-size: var(--font-size-sm);
	}

	.credit :global(a) {
		color: inherit;
	}

	.credit :global(a[rel~='license']) {
		white-space: nowrap;
	}

	.credit :global(a:hover) {
		color: var(--color-text);
	}

	@media (width < 48rem) {
		.profile-header {
			--size-profile-header-avatar: 5rem;
		}

		.name {
			font-size: var(--font-size-2xl);
		}
	}

	@container profile-preview (width < 48rem) {
		.profile-header {
			--size-profile-header-avatar: 5rem;
		}

		.name {
			font-size: var(--font-size-2xl);
		}
	}
</style>
