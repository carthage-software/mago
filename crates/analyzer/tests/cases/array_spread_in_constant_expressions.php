<?php

declare(strict_types=1);

final class SpreadConstants
{
    /** @var list<string> */
    public const BASE = ['id', 'name'];
    public const APPENDED = [...self::BASE, 'email'];
    public const LOCAL = [...['x', 'y'], 'z'];
    public const OVERWRITE = ['a' => 1, ...['a' => 2, 'b' => 3]];
    public const EMPTY = [...[]];
}

const SPREAD_GLOBAL = [...[1, 2], 3];

/** @param list{'id', 'name', 'email'} $columns */
function spread_appended(array $columns): void {}

/** @param list{'x', 'y', 'z'} $letters */
function spread_local(array $letters): void {}

/** @param array{a: 2, b: 3} $map */
function spread_overwrite(array $map): void {}

/** @param array{} $nothing */
function spread_empty(array $nothing): void {}

/** @param list{1, 2, 3} $numbers */
function spread_global(array $numbers): void {}

spread_appended(SpreadConstants::APPENDED);
spread_local(SpreadConstants::LOCAL);
spread_overwrite(SpreadConstants::OVERWRITE);
spread_empty(SpreadConstants::EMPTY);
spread_global(SPREAD_GLOBAL);
