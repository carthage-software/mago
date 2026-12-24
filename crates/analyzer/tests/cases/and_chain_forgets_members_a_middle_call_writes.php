<?php

declare(strict_types=1);

class Counter
{
    public int $n = 1;

    public static ?Counter $last = null;

    public function reset(): bool
    {
        $this->n = 0;

        return true;
    }

    public static function resetLast(): bool
    {
        if (null !== self::$last) {
            self::$last->n = 0;
        }

        return true;
    }
}

function reset_counter(Counter $c): bool
{
    $c->n = 0;

    return true;
}

function via_method(Counter $c): void
{
    if ($c->n === 1 && $c->reset() && $c->n === 0) {
        echo 'reset';
    }
}

function via_argument(Counter $c): void
{
    if ($c->n === 1 && reset_counter($c) && $c->n === 0) {
        echo 'reset';
    }
}

function longer_chain(Counter $c, bool $flag): void
{
    if ($c->n === 1 && $flag && $c->reset() && $c->n === 0) {
        echo 'reset';
    }
}

function call_that_cannot_write(Counter $c, string $s): void
{
    // @mago-expect analysis:redundant-comparison
    // @mago-expect analysis:redundant-logical-operation
    // @mago-expect analysis:impossible-condition
    if ($c->n === 1 && strlen($s) > 1 && $c->n === 0) {
        echo 'never';
    }
}
