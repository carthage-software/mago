<?php

function query(): string
{
    return // @lang MySQL
        <<<'SQL'
        SELECT 1
        SQL;
}

function heredoc(string $table): string
{
    return // @lang MySQL
        <<<SQL
        SELECT * FROM {$table}
        SQL;
}

function generate(): Generator
{
    yield // first
        <<<'TXT'
        one
        TXT;
}
