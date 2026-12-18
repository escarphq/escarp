// SPDX-License-Identifier: AGPL-3.0-only

import type { ArticleSummary } from '#lib/features/articles/types.ts';
import graniteImage from './images/granite.webp';
import lakeBaikalImage from './images/lake-baikal.webp';
import potteryImage from './images/pottery.webp';
import printingPressImage from './images/printing-press.webp';

export interface FixtureArticle extends ArticleSummary {
	featured: boolean;
	changeSummary: string;
}

export const developmentFixtureArticles: FixtureArticle[] = [
	{
		slug: 'lake-baikal',
		title: 'Lake Baikal',
		description: 'Rift lake in southern Siberia and the deepest lake in the world',
		subject: 'Places',
		summary:
			'Lake Baikal in southern Siberia is the deepest lake in the world. It holds roughly a fifth of the planet’s unfrozen fresh water.',
		updatedAt: '2026-11-08T06:50:00Z',
		changeSummary: 'Added the maximum recorded depth',
		featured: true,
		image: {
			src: lakeBaikalImage,
			alt: 'Cape Burkhan, a rocky headland on Olkhon Island, rising from the clear water of Lake Baikal',
			width: 1200,
			height: 798,
			credit: {
				author: 'Vyacheslav Argenberg',
				license: 'CC BY 4.0',
				licenseUrl: 'https://creativecommons.org/licenses/by/4.0/',
				changes: 'resized',
				sourceUrl:
					'https://commons.wikimedia.org/wiki/File:Baikal,_Cape_Burhan,_Olkhon_Island,_Lake_Baikal,_Russia.jpg'
			}
		}
	},
	{
		slug: 'granite',
		title: 'Granite',
		description: 'Coarse-grained intrusive igneous rock',
		subject: 'Nature',
		summary:
			'Granite is a coarse-grained igneous rock composed mainly of quartz and feldspar. It forms from slowly cooling magma deep within the Earth’s crust.',
		updatedAt: '2026-12-02T09:30:00Z',
		changeSummary: 'Clarified the mineral composition',
		featured: true,
		image: {
			src: graniteImage,
			alt: 'A weathered slab of reddish granite lying in grass',
			width: 720,
			height: 475,
			credit: {
				author: 'W.carter',
				license: 'CC0',
				licenseUrl: 'https://creativecommons.org/publicdomain/zero/1.0/',
				sourceUrl: 'https://commons.wikimedia.org/wiki/File:Red_granite_rock_in_Norrkila.jpg'
			}
		}
	},
	{
		slug: 'oak',
		title: 'Oak',
		description: 'Genus of trees and shrubs in the beech family',
		subject: 'Nature',
		summary:
			'Oaks are trees and shrubs of the genus Quercus, found across the Northern Hemisphere. They bear acorns and are valued for their durable wood.',
		updatedAt: '2026-11-14T16:05:00Z',
		changeSummary: 'Added common European species',
		featured: false
	},
	{
		slug: 'coral-reef',
		title: 'Coral reef',
		description: 'Underwater ecosystem built by reef-forming corals',
		subject: 'Nature',
		summary:
			'A coral reef is an underwater ecosystem built from the calcium carbonate skeletons of colonial coral polyps. Reefs shelter a large variety of marine life.',
		updatedAt: '2026-10-21T11:20:00Z',
		changeSummary: 'Expanded the section on reef types',
		featured: false
	},
	{
		slug: 'roman-roads',
		title: 'Roman roads',
		description: 'Road network of the Roman Empire',
		subject: 'History',
		summary:
			'Roman roads were paved routes built to move armies, officials and goods across the Roman Empire. Many followed straight lines and used layered construction for durability.',
		updatedAt: '2026-12-09T08:45:00Z',
		changeSummary: 'Described layered road construction',
		featured: false
	},
	{
		slug: 'silk-road',
		title: 'Silk Road',
		description: 'Network of trade routes between East Asia and the Mediterranean',
		subject: 'History',
		summary:
			'The Silk Road was a network of trade routes linking East Asia with the Mediterranean. Goods, technologies and ideas travelled along it for centuries.',
		updatedAt: '2026-11-03T13:10:00Z',
		changeSummary: 'Added sources for the overland routes',
		featured: false
	},
	{
		slug: 'printing-press',
		title: 'Printing press',
		description: 'Device that transfers ink from type to paper',
		subject: 'History',
		summary:
			'The movable-type printing press, introduced in Europe in the 15th century, made it possible to produce books in large numbers. It greatly lowered the cost of spreading written text.',
		updatedAt: '2026-10-08T10:00:00Z',
		changeSummary: 'Expanded the early history',
		featured: true,
		image: {
			src: printingPressImage,
			alt: 'Engraving of a wooden hand printing press beside a composing stick',
			width: 720,
			height: 533,
			credit: {
				author: 'John Farey',
				license: 'public domain',
				sourceUrl: 'https://commons.wikimedia.org/wiki/File:Printing_press.jpg'
			}
		}
	},
	{
		slug: 'canal-lock',
		title: 'Canal lock',
		description: 'Chamber for moving boats between different water levels',
		subject: 'Technology',
		summary:
			'A canal lock is a chamber with gates at each end that raises or lowers boats between stretches of water at different levels.',
		updatedAt: '2026-12-12T14:25:00Z',
		changeSummary: 'Explained how lock gates are operated',
		featured: false
	},
	{
		slug: 'windmill',
		title: 'Windmill',
		description: 'Structure that converts wind energy into rotational motion',
		subject: 'Technology',
		summary:
			'A windmill converts the energy of the wind into rotational motion using sails. Windmills have been used to grind grain and pump water.',
		updatedAt: '2026-11-27T17:40:00Z',
		changeSummary: 'Added water pumping as a use',
		featured: false
	},
	{
		slug: 'railway',
		title: 'Railway',
		description: 'Transport system of vehicles running on rails',
		subject: 'Technology',
		summary:
			'A railway is a transport system in which vehicles run on fixed tracks made of two parallel rails. It is used to carry passengers and freight.',
		updatedAt: '2026-10-30T07:55:00Z',
		changeSummary: 'Copy edited the introduction',
		featured: false
	},
	{
		slug: 'pottery',
		title: 'Pottery',
		description: 'Craft of making objects from fired clay',
		subject: 'Culture',
		summary:
			'Pottery is the craft of shaping clay into vessels and objects and hardening them by firing. It is one of the oldest human crafts.',
		updatedAt: '2026-12-15T12:00:00Z',
		changeSummary: 'Added typical firing temperatures',
		featured: true,
		image: {
			src: potteryImage,
			alt: 'Decorated clay tagines and ceramic jars on a market shelf in Fez',
			width: 720,
			height: 533,
			credit: {
				author: 'AdilElouarti',
				license: 'CC0',
				licenseUrl: 'https://creativecommons.org/publicdomain/zero/1.0/',
				sourceUrl:
					'https://commons.wikimedia.org/wiki/File:Intricately_decorated_Moroccan_ceramics_and_Zellige_pottery_in_Fes_Medina.jpg'
			}
		}
	},
	{
		slug: 'weaving',
		title: 'Weaving',
		description: 'Textile production by interlacing two sets of threads',
		subject: 'Culture',
		summary:
			'Weaving is a textile craft in which two sets of threads, the warp and the weft, are interlaced to form cloth.',
		updatedAt: '2026-11-19T09:15:00Z',
		changeSummary: 'Explained warp and weft',
		featured: false
	},
	{
		slug: 'origami',
		title: 'Origami',
		description: 'Art of folding paper into shapes and figures',
		subject: 'Culture',
		summary:
			'Origami is the art of folding paper into decorative shapes and figures, traditionally without cutting or gluing.',
		updatedAt: '2026-10-16T15:30:00Z',
		changeSummary: 'Added traditional folding bases',
		featured: false
	},
	{
		slug: 'danube',
		title: 'Danube',
		description: 'Second-longest river in Europe',
		subject: 'Places',
		summary:
			'The Danube is the second-longest river in Europe, flowing from the Black Forest in Germany to the Black Sea. It passes through or along the borders of ten countries.',
		updatedAt: '2026-12-05T18:20:00Z',
		changeSummary: 'Listed the countries along the river',
		featured: false
	}
];
