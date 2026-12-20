<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import ImageCreditText from '#lib/features/articles/ImageCreditText.svelte';
	import NameWithBadges from '#lib/features/badges/NameWithBadges.svelte';
	import { localizedDateTimeFormat } from '#lib/i18n/formatting.ts';
	import { m } from '#lib/paraglide/messages.js';
	import type { PublicProfile } from './api.ts';
	import Avatar from './Avatar.svelte';

	interface Props {
		profile: PublicProfile;
		introducesDocument?: boolean;
		actions?: Snippet;
	}

	let { profile, introducesDocument = false, actions }: Props = $props();

	const registrationFormat = localizedDateTimeFormat({
		month: 'long',
		year: 'numeric',
		timeZone: 'UTC'
	});
</script>

<header class="profile-header">
	<Avatar
		username={profile.username}
		displayName={profile.displayName}
		variants={profile.avatar?.variants ?? []}
		size="profile"
	/>
	<div class="identity">
		<svelte:element this={introducesDocument ? 'p' : 'h1'} class="name">
			<NameWithBadges name={profile.displayName} badges={profile.badges} />
		</svelte:element>
		<p class="username">@{profile.username}</p>
	</div>
	{#if actions}
		<div class="actions">{@render actions()}</div>
	{/if}
	<div class="about">
		{#if profile.biography}
			<p class="biography" lang="" dir="auto">{profile.biography}</p>
		{/if}
		<p class="detail">
			{m.profile_joined({ date: registrationFormat().format(new Date(profile.registeredAt)) })}
		</p>
		{#if profile.avatar}
			<p class="detail">
				{m.profile_avatar_credit()}
				<ImageCreditText credit={profile.avatar.credit} />
			</p>
		{/if}
	</div>
</header>

<style>
	.profile-header {
		display: grid;
		grid-template-columns: auto minmax(0, 1fr) auto;
		align-items: center;
		gap: var(--space-4) var(--space-5);
	}

	.identity {
		display: grid;
		gap: var(--space-1);
	}

	.name {
		font-size: var(--font-size-3xl);
		font-weight: var(--font-weight-semibold);
		letter-spacing: var(--letter-spacing-tight);
		line-height: var(--line-height-tight);
	}

	.username {
		color: var(--color-text-muted);
		overflow-wrap: anywhere;
	}

	.about {
		grid-column: 2 / -1;
		display: grid;
		gap: var(--space-2);
	}

	.biography {
		max-inline-size: var(--measure-reading);
		margin-block-end: var(--space-1);
		line-height: var(--line-height-reading);
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	.detail {
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		overflow-wrap: anywhere;
	}

	@media (width < 48rem) {
		.profile-header {
			grid-template-columns: auto minmax(0, 1fr);
			column-gap: var(--space-4);
		}

		.name {
			font-size: var(--font-size-2xl);
		}

		.actions {
			grid-column: 1 / -1;
		}

		.about {
			grid-column: 1 / -1;
		}
	}

	@container profile-preview (width < 48rem) {
		.profile-header {
			grid-template-columns: auto minmax(0, 1fr);
			column-gap: var(--space-4);
		}

		.name {
			font-size: var(--font-size-2xl);
		}

		.actions {
			grid-column: 1 / -1;
		}

		.about {
			grid-column: 1 / -1;
		}
	}
</style>
