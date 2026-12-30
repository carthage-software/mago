<?php

declare(strict_types=1);

namespace Issue2197;

use UnitEnum;

enum Suit
{
    case Hearts;
    case Spades;

    public const Wild = self::Hearts;
}

enum Level: int
{
    case Low = 1;
    case High = 2;
}

/** @param key-of<Suit> $name */
function suit(string $name): Suit
{
    \Mago\confirm($name, "string('Hearts')|string('Spades')");

    return $name === 'Hearts' ? Suit::Hearts : Suit::Spades;
}

/** @return key-of<Level> */
function level_name(Level $level): string
{
    return $level->name;
}

/**
 * @template T of UnitEnum
 *
 * @param T $case
 *
 * @return key-of<T>
 */
function name_of(UnitEnum $case): string
{
    return $case->name;
}

/** @return array<key-of<Level>, value-of<Level>> */
function levels(): array
{
    return ['Low' => 1, 'High' => 2];
}

suit('Hearts');
suit('Wild'); // @mago-expect analysis:invalid-argument
suit(Suit::Spades->name);

\Mago\confirm(level_name(Level::Low), "string('High')|string('Low')");
\Mago\confirm(name_of(Suit::Spades), "string('Spades')");
