// Migrated from aria2 test/AsyncNameResolverTest.cc
//
// The C++ AsyncNameResolverTest fixture registers an empty test suite: it
// declares setUp()/tearDown() but no CPPUNIT_TEST entries, so there are no
// test methods to migrate. This file is intentionally test-free.
//
// See aria2-src/test/AsyncNameResolverTest.cc:
//
//   class AsyncNameResolverTest : public CppUnit::TestFixture {
//     CPPUNIT_TEST_SUITE(AsyncNameResolverTest);
//     CPPUNIT_TEST_SUITE_END();
//   public:
//     void setUp() {}
//     void tearDown() {}
//   };