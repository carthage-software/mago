<?php

declare(strict_types=1);

/**
 * @param iterable<int, string> $_strings
 */
function empty_generator_closure_yields_never_take(iterable $_strings): void {}

function empty_generator_closure_yields_never(): void
{
    $empty = function () {
        return;
        // @mago-expect analysis:unevaluated-code
        yield;
    };

    empty_generator_closure_yields_never_take($empty());

    $one = function () {
        yield 1;
    };

    // @mago-expect analysis:possibly-invalid-argument
    empty_generator_closure_yields_never_take($one());
}
