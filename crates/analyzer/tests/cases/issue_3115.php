<?php

declare(strict_types=1);

/** @phpstan-assert true $value */
function issue_3115_assert_true(mixed $value): void
{
    assert($value === true);
}

function issue_3115_written_by_another_closure(): ?string
{
    $synced = false;

    $read = static function () use (&$synced): ?string {
        return $synced ? 'synced' : null;
    };

    $sync = static function () use (&$synced): void {
        $synced = true;
    };

    $sync();

    return $read();
}

function issue_3115_written_by_the_enclosing_scope(): void
{
    $locked = false;

    $check = static function () use (&$locked): void {
        issue_3115_assert_true($locked);
    };

    $locked = true;
    $check();
}
