<?php

declare(strict_types=1);

function literal_reassigned_before_the_call(string $source): void
{
    $value = 'a';
    $get = static function () use (&$value): string {
        return $value;
    };
    $value = $source;
    $result = $get();
    if ($result === '') {
        echo 'empty';
    }
}

/**
 * @param array<string, string|false> $env
 *
 * @return array<string, string|false>
 */
function declared_false_is_kept(false|string $x, array $env): array
{
    $f = static function () use (&$x, &$env): void {
        if (rand(0, 1)) {
            $x = 'y';
        }

        $env['k'] = 'x';
    };
    $f();

    // @mago-expect analysis:redundant-comparison
    // @mago-expect analysis:impossible-condition
    if ($x === true) {
        echo 'never';
    }

    return $env;
}

function written_flag(): bool
{
    $done = false;
    $f = static function () use (&$done): void {
        $done = true;
    };
    $f();

    if ($done) {
        return true;
    }

    return false;
}
