<?php

declare(strict_types=1);

use MongoDB\Driver\ClientEncryption;

/**
 * @return 'String'
 */
function issue_3163_string_algorithm(): string
{
    return ClientEncryption::ALGORITHM_STRING;
}

/**
 * @return list<'prefix'|'suffix'|'substring'>
 */
function issue_3163_string_query_types(): array
{
    return [
        ClientEncryption::QUERY_TYPE_PREFIX,
        ClientEncryption::QUERY_TYPE_SUFFIX,
        ClientEncryption::QUERY_TYPE_SUBSTRING,
    ];
}
