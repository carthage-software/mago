<?php

declare(strict_types=1);

/** @param Closure(): void $callback */
function run_now(Closure $callback): void
{
    $callback();
}

function bound_to_a_name(bool $flag): string
{
    if ($flag) {
        $value = 1;
    }

    $reference = &$value;

    return $reference === null && $value === null ? 'null' : 'int';
}

function bound_in_a_list(bool $flag): int
{
    if ($flag) {
        $value = 'a';
    }

    $list = [&$value];
    \Mago\confirm($list, "list{null|string('a')}");

    return count($list);
}

function captured_when_it_may_be_missing(bool $flag): string
{
    if ($flag) {
        $value = 'a';
    }

    $closure = static function () use (&$value): void {
        \Mago\confirm($value, 'int(1)|null|string');
        $value = 1;
    };
    \Mago\confirm($value, "int(1)|null|string('a')");
    $closure();

    return $value === null ? 'null' : (string) $value;
}

function captured_but_only_read(bool $flag): string
{
    if ($flag) {
        $value = 'a';
    }

    run_now(static function () use (&$value): void {
        echo $value ?? 'none';
    });

    return $value ?? 'none';
}

function captured_when_it_is_missing(): int
{
    $closure = static function () use (&$value): void {
        $value = 1;
    };

    if ($value === null) {
        $closure();

        return 0;
    }

    return $value;
}
