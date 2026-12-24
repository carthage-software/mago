<?php

declare(strict_types=1);

function type_assertion_rules_out_null_in_clauses_take(string $value): void
{
    echo $value;
}

function type_assertion_rules_out_null_in_clauses_iterable(?iterable $items, ?string $name): void
{
    if ($items === null || $name !== null) {
        if (is_iterable($items)) {
            type_assertion_rules_out_null_in_clauses_take($name);
        }
    }
}

function type_assertion_rules_out_null_in_clauses_early_return(?array $items, ?string $name): void
{
    if ($items !== null && $name === null) {
        return;
    }

    if (is_array($items)) {
        type_assertion_rules_out_null_in_clauses_take($name);
    }
}

final class TypeAssertionRulesOutNullInClausesNode
{
}

function type_assertion_rules_out_null_in_clauses_instanceof(?TypeAssertionRulesOutNullInClausesNode $node, ?string $name): void
{
    if ($name !== null || $node === null) {
        if ($node instanceof TypeAssertionRulesOutNullInClausesNode) {
            type_assertion_rules_out_null_in_clauses_take($name);
        }
    }
}

/**
 * @param array<string, mixed> $data
 */
function type_assertion_rules_out_null_in_clauses_extract(array $data, bool $flag): mixed
{
    extract($data, EXTR_SKIP);
    if ($flag) {
        if ($object !== null) {
            echo 1;
        }
    }

    return $object;
}
