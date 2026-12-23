<?php

declare(strict_types=1);

/**
 * @param array<string, mixed> $values
 */
function arrow_function_sees_extracted_variables(array $values): Closure
{
    extract($values);

    return fn(): mixed => $extracted;
}
