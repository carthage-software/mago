<?php

function query(): string
{
    return // @lang MySQL
        <<<'SQL'
            SELECT 1
            SQL;
}

function query_hash(): string
{
    return // @lang MySQL
        <<<SQL
            SELECT 1
            SQL;
}

function query_own_line(): string
{
    return (
        // @lang MySQL
        <<<'SQL'
            SELECT 1
            SQL
    );
}

function query_block(): string
{
    return /** @lang PostgreSQL */ <<<SQL
        SELECT 1
        SQL;
}

function query_argument(): string
{
    return foo(
        // @lang MySQL
        <<<'SQL'
            SELECT 1
            SQL,
    );
}

function query_assignment(): string
{
    $query =
        // @lang MySQL
        <<<'SQL'
            SELECT 1
            SQL;

    return $query;
}

function query_array(): array
{
    return [
        'query' =>
            // @lang MySQL
            <<<'SQL'
                SELECT 1
                SQL,
    ];
}

function query_yield(): Generator
{
    yield // @lang MySQL
        <<<'SQL'
            SELECT 1
            SQL;
}

function value_after_comment(): string
{
    return $value; // not a heredoc
}
