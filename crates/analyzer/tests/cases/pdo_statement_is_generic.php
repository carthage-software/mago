<?php

declare(strict_types=1);

/**
 * @extends PDOStatement<array<string, mixed>>
 */
final class PdoStatementRows extends PDOStatement
{
}

/**
 * @param PDOStatement<array<string, mixed>> $statement
 *
 * @return list<array<string, mixed>>
 */
function pdo_statement_is_generic(PDOStatement $statement): array
{
    $rows = [];
    foreach ($statement as $index => $row) {
        $rows[$index] = $row;
    }

    return array_values($rows);
}

/**
 * @param PDOStatement $statement
 *
 * @throws PDOException
 */
function pdo_statement_without_arguments(PDOStatement $statement): int
{
    return $statement->rowCount();
}
