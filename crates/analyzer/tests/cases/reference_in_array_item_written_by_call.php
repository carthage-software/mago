<?php

declare(strict_types=1);

/**
 * @param array<string, mixed> $context
 */
function reference_in_array_item_sink(array $context): void
{
    var_dump($context);
}

function reference_in_array_item_written_by_call(): void
{
    $context = [];
    $errors = [];
    $context['errors'] = &$errors;
    reference_in_array_item_sink($context);

    if ($errors === []) {
        echo 'empty';
    }
}

function reference_in_nested_array_item_written_by_call(): void
{
    $context = [];
    $errors = [];
    $context['a']['b'] = &$errors;
    reference_in_array_item_sink($context);

    if ($errors === []) {
        echo 'empty';
    }
}
