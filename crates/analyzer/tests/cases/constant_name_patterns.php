<?php

declare(strict_types=1);

namespace ConstantNamePatterns;

final class Color
{
    public const RED_100_HEX = '#fee';
    public const RED_900_HEX = '#700';
    public const RED_900_RGB = [120, 0, 0];
    public const BLUE_100_HEX = '#eef';
    public const RED_HEX = '#f00';
}

enum Suit
{
    case BlackClubs;
    case BlackSpades;
    case RedHearts;
}

/** @param Color::RED_*_HEX $color */
function paint(string $color): void
{
    \Mago\confirm($color, "string('#700')|string('#fee')");
}

/** @param Color::*E*_100_* $color */
function paint_light(string $color): void
{
    \Mago\confirm($color, "string('#eef')|string('#fee')");
}

/** @param Suit::B*k*s $suit */
function play(Suit $suit): void
{
    \Mago\confirm($suit, 'enum(ConstantNamePatterns\Suit::BlackClubs)|enum(ConstantNamePatterns\Suit::BlackSpades)');
}

/** @return Color::RED_*_HEX a dark or a light red */
function red(): string
{
    return Color::RED_100_HEX;
}

paint(red());
paint(Color::RED_900_HEX);
paint(Color::BLUE_100_HEX); // @mago-expect analysis:invalid-argument
paint(Color::RED_HEX); // @mago-expect analysis:invalid-argument
paint_light(Color::BLUE_100_HEX);
play(Suit::BlackClubs);
play(Suit::RedHearts); // @mago-expect analysis:invalid-argument
