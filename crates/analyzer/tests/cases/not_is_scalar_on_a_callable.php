<?php

declare(strict_types=1);

function negated(callable $c): void
{
    if (!is_scalar($c)) {
        // @mago-expect analysis:impossible-type-comparison
        // @mago-expect analysis:impossible-condition
        if (is_string($c)) {
            echo 'never';
        }
    }
}

function else_branch(callable|int $c): void
{
    if (is_scalar($c)) {
        return;
    }

    // @mago-expect analysis:impossible-type-comparison
    // @mago-expect analysis:impossible-condition
    if (is_int($c)) {
        echo 'never';
    }
}
