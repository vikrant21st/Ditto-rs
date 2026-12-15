#include "sqlite3mc_amalgamation.h"

#include <cstdint>

extern "C" int ditto_legacy_execute_fixture(const char *path, const char *sql) {
    sqlite3 *database = nullptr;
    int result = sqlite3_open(path, &database);
    if (result != SQLITE_OK) {
        sqlite3_close(database);
        return result;
    }

    char *error_message = nullptr;
    result = sqlite3_exec(database, sql, nullptr, nullptr, &error_message);
    sqlite3_free(error_message);

    const int close_result = sqlite3_close(database);
    return result == SQLITE_OK ? close_result : result;
}

extern "C" int ditto_legacy_main_row_count(const char *path, std::int64_t *row_count) {
    if (row_count == nullptr) {
        return SQLITE_MISUSE;
    }

    sqlite3 *database = nullptr;
    int result = sqlite3_open_v2(path, &database, SQLITE_OPEN_READONLY, nullptr);
    if (result != SQLITE_OK) {
        sqlite3_close(database);
        return result;
    }

    sqlite3_stmt *statement = nullptr;
    result = sqlite3_prepare_v2(database, "SELECT COUNT(*) FROM Main", -1, &statement, nullptr);
    if (result == SQLITE_OK) {
        result = sqlite3_step(statement);
        if (result == SQLITE_ROW) {
            *row_count = sqlite3_column_int64(statement, 0);
            result = SQLITE_OK;
        }
    }

    const int finalize_result = sqlite3_finalize(statement);
    const int close_result = sqlite3_close(database);
    if (result != SQLITE_OK) {
        return result;
    }
    return finalize_result == SQLITE_OK ? close_result : finalize_result;
}
