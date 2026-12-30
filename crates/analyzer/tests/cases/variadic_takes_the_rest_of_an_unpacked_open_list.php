<?php

declare(strict_types=1);

function variadic_takes_the_rest_of_an_unpacked_open_list_add(string $label, int ...$numbers): void
{
    echo $label, count($numbers);
}

/**
 * @param list{string, ...<int>} $args
 */
function variadic_takes_the_rest_of_an_unpacked_open_list(array $args): void
{
    variadic_takes_the_rest_of_an_unpacked_open_list_add(...$args);
}

/**
 * @param list{string, ...<string>} $args
 */
function variadic_checks_the_rest_of_an_unpacked_open_list(array $args): void
{
    // @mago-expect analysis:invalid-argument
    variadic_takes_the_rest_of_an_unpacked_open_list_add(...$args);
}
