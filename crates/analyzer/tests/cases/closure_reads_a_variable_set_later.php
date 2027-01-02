<?php

declare(strict_types=1);

function quiet_handler(): void
{
    $previous = set_error_handler(static function (int $type, string $message) use (&$previous): bool {
        return is_callable($previous) && $previous($type, $message) === true;
    });
}

function handler_declared_first(): void
{
    $previous = null;
    $previous = set_error_handler(static function (int $type, string $message) use (&$previous): bool {
        return is_callable($previous) && $previous($type, $message) === true;
    });
}

function still_null_outside(): void
{
    $found = null;
    $read = static function () use (&$found): bool {
        return $found !== null;
    };

    \Mago\confirm($found, 'null');

    $read();
}

function still_null_outside_after_a_dump(): void
{
    $found = null;
    $dump = static function () use (&$found): void {
        var_dump($found);
    };

    \Mago\confirm($found, 'null');

    $dump();
}

function reset_by_the_closure(): void
{
    $cache = null;
    $reset = static function () use (&$cache): void {
        if ($cache !== null) {
            echo 'had one';
        }

        $cache = null;
    };

    $cache = 'a';
    $reset();
}

/** @param array{value: mixed} $data */
function returns_what_it_wrote(array $data): void
{
    $value = null;
    $read = static function () use (&$value, $data): int {
        $value = $data['value']; // @mago-expect analysis:mixed-assignment

        return $value; // @mago-expect analysis:mixed-return-statement
    };

    $read();
}
