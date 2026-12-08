<?php

declare(strict_types=1);

function pdo_error_message(PDO $pdo): string
{
    $info = $pdo->errorInfo();
    if ($info[2] === null) {
        return 'no error';
    }

    return $info[2];
}

function statement_error_code(PDOStatement $statement): int
{
    return $statement->errorInfo()[1] ?? 0;
}
