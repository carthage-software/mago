<?php

declare(strict_types=1);

function search_one(LDAP\Connection $connection): LDAP\Result|false
{
    return ldap_search($connection, 'dc=x', 'cn=*');
}

/**
 * @param list<LDAP\Connection> $connections
 *
 * @return list<LDAP\Result|false>|false
 */
function search_many(array $connections): array|false
{
    return ldap_search($connections, 'dc=x', 'cn=*');
}
