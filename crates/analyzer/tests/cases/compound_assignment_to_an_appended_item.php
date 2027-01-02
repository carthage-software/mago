<?php

declare(strict_types=1);

/**
 * @param list<string> $names
 */
function append_a_name(array $names, string $name): void
{
    $names[] .= $name;

    \Mago\confirm($names, 'non-empty-list<string>');
}

/**
 * @param list<int> $numbers
 */
function append_numbers(array $numbers, int $number): void
{
    $numbers[] += $number;
    $numbers[] -= $number;
    $numbers[] *= $number;
    $numbers[] |= $number;
    $numbers[] ^= $number;
    $numbers[] &= $number;

    \Mago\confirm($numbers, 'non-empty-list<int>');
}

/**
 * @param array<string, list<int>> $groups
 */
function append_below_an_item(array $groups, int $number): void
{
    // @mago-expect analysis:possibly-undefined-string-array-index
    $groups['a'][] += $number;

    \Mago\confirm($groups, "array{'a': non-empty-list<int>, ...<string, list<int>>}");
}

function append_a_step(): void
{
    $list = [5];
    $list[]++;
    ++$list[];

    \Mago\confirm($list, 'list{int(5), int(1), int(1)}');
}

function append_an_unchanged_null(): void
{
    $list = [5];
    // @mago-expect analysis:invalid-operand
    $list[]--;

    \Mago\confirm($list, 'list{int(5), null}');
}

final class AppendedGroups
{
    /**
     * @var array<string, list<int>>
     */
    public array $groups = [];

    /**
     * @var list<string>
     */
    public static array $names = [];

    public function add(int $number, string $name): void
    {
        // @mago-expect analysis:possibly-undefined-string-array-index
        $this->groups['a'][] += $number;
        self::$names[] .= $name;
    }
}

/**
 * @param list<int> $numbers
 */
function append_if_missing(array $numbers): void
{
    // @mago-expect analysis:array-append-in-read-context
    $numbers[] ??= 1;
}
