<?php

declare(strict_types=1);

/** @return mixed */
function fall_off_mixed(string $line)
{
    echo $line;
}

/** @return ?int */
function fall_off_nullable(bool $flag)
{
    if ($flag) {
        return 1;
    }
}

/** @return ($value is string ? int : null) */
function fall_off_conditional(mixed $value)
{
    if (is_string($value)) {
        return 1;
    }
}

/** @return ($value is string ? int : void) */
function fall_off_conditional_void(mixed $value)
{
    if (is_string($value)) {
        return 1;
    }
}

abstract class FallOffCommand
{
    /** @return mixed */
    abstract public function handle();
}

final class FallOffGreet extends FallOffCommand
{
    public function handle()
    {
        echo 'hello';
    }
}

// @mago-expect analysis:missing-return-statement
function fall_off_native_mixed(): mixed
{
    echo 'x';
}

// @mago-expect analysis:missing-return-statement
function fall_off_native_nullable(): ?int
{
    echo 'x';
}

// @mago-expect analysis:missing-return-statement
/** @return int */
function fall_off_int()
{
    echo 'x';
}

// @mago-expect analysis:missing-return-statement
/** @return non-empty-mixed */
function fall_off_non_empty_mixed()
{
    echo 'x';
}

// @mago-expect analysis:missing-return-statement
/** @return never */
function fall_off_never()
{
    echo 'x';
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return T
 *
 * @mago-expect analysis:missing-return-statement
 */
function fall_off_template(mixed $value)
{
    if ($value === 1) {
        return $value;
    }
}
